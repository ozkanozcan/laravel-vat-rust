use std::fmt;
use std::str::FromStr;

/// A country or territory with its own VAT number scheme.
///
/// The 27 EU member states, Northern Ireland (`XI`, for goods under the Windsor Framework), Great
/// Britain (`GB`), Switzerland and Norway.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Country {
    /// Austria.
    At,
    /// Belgium.
    Be,
    /// Bulgaria.
    Bg,
    /// Cyprus.
    Cy,
    /// Czechia.
    Cz,
    /// Germany.
    De,
    /// Denmark.
    Dk,
    /// Estonia.
    Ee,
    /// Greece. Its VAT prefix is `EL`, its ISO 3166 code is `GR`.
    El,
    /// Spain.
    Es,
    /// Finland.
    Fi,
    /// France.
    Fr,
    /// Croatia.
    Hr,
    /// Hungary.
    Hu,
    /// Ireland.
    Ie,
    /// Italy.
    It,
    /// Lithuania.
    Lt,
    /// Luxembourg.
    Lu,
    /// Latvia.
    Lv,
    /// Malta.
    Mt,
    /// Netherlands.
    Nl,
    /// Poland.
    Pl,
    /// Portugal.
    Pt,
    /// Romania.
    Ro,
    /// Sweden.
    Se,
    /// Slovenia.
    Si,
    /// Slovakia.
    Sk,
    /// Northern Ireland (`XI`), treated like an EU member state for goods.
    Xi,
    /// Great Britain (`GB`), not part of the EU and not in VIES.
    Gb,
    /// Switzerland and Liechtenstein (`CHE-...`, with the `MWST`, `TVA` or `IVA` suffix).
    Ch,
    /// Norway (`MVA`).
    No,
}

impl Country {
    /// Every supported country, EU member states first.
    pub const ALL: [Country; 31] = [
        Self::At,
        Self::Be,
        Self::Bg,
        Self::Cy,
        Self::Cz,
        Self::De,
        Self::Dk,
        Self::Ee,
        Self::El,
        Self::Es,
        Self::Fi,
        Self::Fr,
        Self::Hr,
        Self::Hu,
        Self::Ie,
        Self::It,
        Self::Lt,
        Self::Lu,
        Self::Lv,
        Self::Mt,
        Self::Nl,
        Self::Pl,
        Self::Pt,
        Self::Ro,
        Self::Se,
        Self::Si,
        Self::Sk,
        Self::Xi,
        Self::Gb,
        Self::Ch,
        Self::No,
    ];

    /// The prefix used in VAT numbers and by VIES: `EL` for Greece, `XI` for Northern Ireland.
    #[must_use]
    pub const fn vat_prefix(self) -> &'static str {
        match self {
            Self::At => "AT",
            Self::Be => "BE",
            Self::Bg => "BG",
            Self::Cy => "CY",
            Self::Cz => "CZ",
            Self::De => "DE",
            Self::Dk => "DK",
            Self::Ee => "EE",
            Self::El => "EL",
            Self::Es => "ES",
            Self::Fi => "FI",
            Self::Fr => "FR",
            Self::Hr => "HR",
            Self::Hu => "HU",
            Self::Ie => "IE",
            Self::It => "IT",
            Self::Lt => "LT",
            Self::Lu => "LU",
            Self::Lv => "LV",
            Self::Mt => "MT",
            Self::Nl => "NL",
            Self::Pl => "PL",
            Self::Pt => "PT",
            Self::Ro => "RO",
            Self::Se => "SE",
            Self::Si => "SI",
            Self::Sk => "SK",
            Self::Xi => "XI",
            Self::Gb => "GB",
            Self::Ch => "CH",
            Self::No => "NO",
        }
    }

    /// The ISO 3166-1 alpha-2 code: `GR` for Greece. Northern Ireland has none and returns `GB`.
    #[must_use]
    pub const fn iso_code(self) -> &'static str {
        match self {
            Self::El => "GR",
            Self::Xi => "GB",
            other => other.vat_prefix(),
        }
    }

    /// Parse a VAT prefix or an ISO country code, case-insensitive. `GR` and `EL` both give
    /// Greece, `UK` is accepted as Great Britain and `CHE` as Switzerland.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        let code = code.trim().to_ascii_uppercase();

        match code.as_str() {
            "GR" => Some(Self::El),
            "UK" => Some(Self::Gb),
            "CHE" => Some(Self::Ch),
            other => Self::ALL.into_iter().find(|country| country.vat_prefix() == other),
        }
    }

    /// Whether the country is an EU member state (Northern Ireland is not, see [`Self::in_vies`]).
    #[must_use]
    pub const fn is_eu(self) -> bool {
        !matches!(self, Self::Xi | Self::Gb | Self::Ch | Self::No)
    }

    /// Whether VIES can check numbers of this country: the EU member states and Northern Ireland.
    #[must_use]
    pub const fn in_vies(self) -> bool {
        !matches!(self, Self::Gb | Self::Ch | Self::No)
    }

    /// The English country name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::At => "Austria",
            Self::Be => "Belgium",
            Self::Bg => "Bulgaria",
            Self::Cy => "Cyprus",
            Self::Cz => "Czechia",
            Self::De => "Germany",
            Self::Dk => "Denmark",
            Self::Ee => "Estonia",
            Self::El => "Greece",
            Self::Es => "Spain",
            Self::Fi => "Finland",
            Self::Fr => "France",
            Self::Hr => "Croatia",
            Self::Hu => "Hungary",
            Self::Ie => "Ireland",
            Self::It => "Italy",
            Self::Lt => "Lithuania",
            Self::Lu => "Luxembourg",
            Self::Lv => "Latvia",
            Self::Mt => "Malta",
            Self::Nl => "Netherlands",
            Self::Pl => "Poland",
            Self::Pt => "Portugal",
            Self::Ro => "Romania",
            Self::Se => "Sweden",
            Self::Si => "Slovenia",
            Self::Sk => "Slovakia",
            Self::Xi => "Northern Ireland",
            Self::Gb => "United Kingdom (Great Britain)",
            Self::Ch => "Switzerland",
            Self::No => "Norway",
        }
    }
}

impl fmt::Display for Country {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.vat_prefix())
    }
}

/// The text is not a known country code.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown country code `{0}`")]
pub struct UnknownCountry(pub String);

impl FromStr for Country {
    type Err = UnknownCountry;

    fn from_str(code: &str) -> Result<Self, Self::Err> {
        Self::from_code(code).ok_or_else(|| UnknownCountry(code.to_owned()))
    }
}
