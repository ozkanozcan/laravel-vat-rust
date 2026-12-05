# laravel-vat

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

VAT numbers, rates and calculations for [Laravel Rust](https://laravel.com/rust): offline validation of VAT numbers
for the EU, the UK, Switzerland and Norway, online checks with the official VIES and HMRC APIs, VAT rates with a data
version date, exact decimal calculations and a reverse charge helper. It is the Rust counterpart of
[`mpociot/vat-calculator`](https://github.com/mpociot/vat-calculator),
[`ibericode/vat`](https://github.com/ibericode/vat) and [`dragonbe/vies`](https://github.com/DragonBe/vies).

> **Beta notice.** Laravel Rust (`laravel-rust` 0.1.x and 0.2.x) is pre-1.0 and its API may change. All framework code lives in
> the `integration` module behind the `laravel` feature, so a framework change only touches that layer. Everything else
> does not depend on the framework.

> **Not tax advice.** The rates, the reverse charge helper and the validators are tools for quick decisions and
> display. Rules have exceptions (thresholds, special schemes, place of supply). Ask a tax advisor for yours.

## Installation

```shell
cargo add laravel-vat
```

Without the framework:

```shell
cargo add laravel-vat --no-default-features
```

## Register the provider

Laravel Rust has no package auto-discovery. Add the provider in `src/app.rs`:

```rust
use laravel::Application;
use laravel_vat::VatServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(VatServiceProvider);
})
```

It registers the `vat` config section, a `VatChecker` singleton (VIES, plus HMRC when credentials are set, plus an
in-memory cache) and the `vat:check` command.

## Configuration

| Variable | Default | Meaning |
| --- | --- | --- |
| `VAT_DEFAULT_COUNTRY` | none | Country assumed for numbers typed without prefix (`DE`, `GR`, `GB`). |
| `VAT_VIES_URL` | official REST endpoint | VIES base URL, for proxies and tests. |
| `VAT_VIES_TIMEOUT` | `10` | VIES (and HMRC) request timeout in seconds. |
| `VAT_VIES_CONNECT_TIMEOUT` | `5` | Connect timeout in seconds. |
| `VAT_REQUESTER` | none | Your own EU VAT number. With it VIES returns a consultation number as proof of the check. |
| `VAT_VIES_TEST_SERVICE` | `false` | Call VIES's `check-vat-test-service`, which answers from fixed scenarios. |
| `VAT_CACHE_TTL` | `86400` | Seconds to cache definitive answers in memory. `0` turns the cache off. |
| `HMRC_CLIENT_ID`, `HMRC_CLIENT_SECRET` | none | HMRC Developer Hub application credentials. Without them `GB` numbers cannot be checked online. The secret is never logged. |
| `HMRC_SANDBOX` | `false` | Use the HMRC sandbox (mock numbers). |
| `HMRC_BASE_URL` | production | HMRC base URL override. |
| `HMRC_REQUESTER` | none | Your own UK VAT number. With it HMRC returns a reference number. |

## Validation rule

`VatNumberRule` has three variants:

```rust
use laravel_vat::{Outage, VatNumberRule};

#[laravel::input]
#[validate(anyone)]
struct Company {
    // Structure only.
    #[validate(VatNumberRule::format())]
    quick: String,
    // Structure and check digit, no network.
    #[validate(VatNumberRule::checksum())]
    offline: String,
    // Check digit, then VIES (EU, Northern Ireland) or HMRC (GB, when configured).
    #[validate(required, VatNumberRule::online().country_field("country"))]
    vat_id: String,
    country: String,
}
```

- A number typed without a country prefix belongs to `.country(Country::De)`, to the value of another input field
  (`.country_field("country")`, `DE` or `GR`) or to `VAT_DEFAULT_COUNTRY`, in that order.
- Member state downtime is common. By default the online rule rejects the field with "could not be verified right now,
  try again later". `.on_outage(Outage::Accept)` accepts the number on the strength of the offline check,
  `.on_outage(Outage::Fail)` lets a `503` reach the error handler.
- A request the service refuses (blocked IP, wrong credentials) is a `500` or `503`, never a field error.
- Switzerland, Norway and `GB` without HMRC credentials have no online service here and pass on the offline check.
- Replace the message with `VatNumberRule::online().message("...")`.

## Offline validation

```rust
use laravel_vat::{Country, VatNumber, validate_format};

let number = VatNumber::parse("de 136.695.976")?;      // format + check digit
assert_eq!(number.to_string(), "DE136695976");

let greek = VatNumber::parse("GR094259216")?;          // GR and EL both work
assert_eq!(greek.to_string(), "EL094259216");

let swiss = VatNumber::parse("CHE-116.281.710 MWST")?;
assert_eq!(swiss.formatted(), "CHE-116.281.710 MWST");

let bare = VatNumber::parse_for("136 695 976", Country::De)?;   // default country
let loose = validate_format("DE136695977", None)?;              // wrong check digit still passes
```

Supported: AT, BE, BG, CY, CZ, DE, DK, EE, EL, ES, FI, FR, HR, HU, IE, IT, LT, LU, LV, MT, NL, PL, PT, RO, SE, SI, SK,
XI (Northern Ireland), GB (9 or 12 digits, `GD`/`HA`), CH (`CHE-...` with `MWST`, `TVA` or `IVA`) and NO (`MVA`).
Each country has its own length, character and check digit rules. Personal numbers that carry a birth date (CZ, LV) are
checked for a plausible date. Normalization removes spaces, dots, dashes and slashes, upper-cases, pads Belgian and
Greek numbers that lost their leading zero and strips the Swiss and Norwegian suffixes.

## Online checks

```rust
use laravel_vat::{Error, VatChecker, ViesClient, ViesSettings};

let checker = VatChecker::new(ViesClient::new(ViesSettings::default())?);

match checker.check("DE136695976", None).await {
    Ok(check) if check.valid => println!("{:?} {:?}", check.name, check.address),
    Ok(_) => println!("not registered"),
    Err(error) if error.is_invalid_number() => println!("not a VAT number"),
    Err(error) if error.is_service_unavailable() => println!("try again later"),
    Err(error) => println!("{error}"),
}
```

An unregistered number is **not** an error: the check succeeds with `valid == false`. Errors mean the question could not
be answered, and the `Error` variants tell them apart: `InvalidNumber`, `Unsupported`, `ServiceUnavailable` (member state
down, `MS_UNAVAILABLE`, `SERVICE_UNAVAILABLE`, concurrency limits, HTTP 5xx and 429), `Timeout`, `Rejected` (blocked IP,
bad requester data), `Authentication` (HMRC credentials), `Transport` and `InvalidResponse`.

- **VIES** uses the official REST API (`/check-vat-number`) of the European Commission. With `VAT_REQUESTER` set it sends
  `requesterMemberStateCode` and `requesterNumber` and returns the `requestIdentifier` as `consultation_number`.
  `ViesClient::check_with` also sends trader details for approximate matching, and `ViesClient::status` reads
  `/check-status`.
- **HMRC** uses "Check a UK VAT number" version 2: OAuth 2.0 client credentials (the token is fetched and cached for
  you), the `read:vat` scope and the `application/vnd.hmrc.2.0+json` accept header. Register an application in the
  [HMRC Developer Hub](https://developer.service.hmrc.gov.uk/) first (it takes about two weeks) and test in the sandbox.
- **Caching.** `VatChecker::with_cache` takes any implementation of the `VatCache` trait (`get` and `put` with a TTL).
  `MemoryCache` is included. Only definitive answers are cached, never outages, and answers with a consultation number
  are never reused because they prove one specific check.
- Switzerland and Norway are not covered by VIES or HMRC and give `Error::Unsupported`.

## Rates and calculations

```rust
use laravel_vat::{Calculator, Country, rates};

let germany = rates::rates(Country::De).unwrap();
println!("{} reduced {:?}", germany.standard, germany.reduced);   // 19 [7]
println!("data of {}", rates::data_version());                    // 2026-12-02

let amounts = Calculator::new().from_net("100.00".parse()?, germany.standard)?;
assert_eq!(amounts.gross.to_string(), "119.00");
let back = Calculator::new().from_gross("119.00".parse()?, germany.standard)?;
assert_eq!(back.net.to_string(), "100.00");
```

Amounts and rates are `rust_decimal::Decimal`, never floating point. The tax is rounded once (two places, half away
from zero by default, configurable) so that `net + tax == gross` always holds.

The bundled rates (`data/rates.csv`, `data/VERSION`) come from the EU Taxes in Europe Database (TEDB) for the 27 member
states and from GOV.UK, the Swiss ESTV and Skatteetaten for the UK, Switzerland and Norway. See
[`data/SOURCES.md`](data/SOURCES.md). **Rates change**, usually on 1 January or 1 July: check `rates::data_version()`
and update with the steps in `SOURCES.md`, or load your own table with `RateTable::from_csv`. Regional rates (the Azores,
the French overseas departments and so on) are not included.

### Reverse charge

```rust
use laravel_vat::{Country, Treatment, treatment};

assert_eq!(treatment(Country::De, Country::Fr, true), Treatment::ReverseCharge);   // validated B2B
assert_eq!(treatment(Country::De, Country::Fr, false), Treatment::Destination);    // B2C: buyer's rate
assert_eq!(treatment(Country::De, Country::De, true), Treatment::Domestic);
assert_eq!(treatment(Country::De, Country::Ch, true), Treatment::OutsideScope);
```

Simplifications: the destination principle for consumers (as with the One Stop Shop), no thresholds, no exemptions or
special schemes, no goods-versus-services distinction, Northern Ireland counts as part of the EU VAT area. It is not
tax advice.

## Country from the visitor's IP

Not included, to avoid coupling this crate to a geolocation package. If you use `laravel-geoip`, resolve the country
yourself and pass it in: `VatNumberRule::online().country(country)` for a fixed country, or
`VatNumber::parse_for(input, country)` in your own code. A guessed country is only a hint for numbers typed without a
prefix.

## The `vat:check` command

```shell
cargo run -- vat:check DE136695976
cargo run -- vat:check "136 695 976" --country=DE --offline
```

## Feature flags

| Feature | Default | Meaning |
| --- | --- | --- |
| `laravel` | yes | The Laravel Rust integration: config section, provider, validation rule, command. |

`--no-default-features` leaves the framework-independent core (validation, VIES, HMRC, cache, rates, calculator).

## Testing

```shell
cargo test
cargo test --no-default-features
```

The tests never reach VIES or HMRC. They use mock servers (`wiremock`), including the documented VIES error codes and
outage responses, the HMRC OAuth flow and failures, and the framework's own testing utilities. The valid VAT numbers
in the tests are published examples or numbers built from the documented algorithms, not real companies. VIES also
offers a test service for your own integration tests: set `VAT_VIES_TEST_SERVICE=true`.

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-vat-rust): I reply within one working day.

## License

MIT. See [LICENSE](LICENSE).
