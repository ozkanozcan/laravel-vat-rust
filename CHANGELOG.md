# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.1.4] - 2026-12-25

### Changed

- Accept Laravel Rust 0.5 as well as 0.1 to 0.4 (`laravel-rust = ">=0.1, <0.6"`). No code changes; the package builds
  and its tests pass on 0.5.

## [0.1.3] - 2026-12-18

### Changed

- The `laravel` feature now accepts Laravel Rust 0.4 as well as 0.1, 0.2 and 0.3 (`laravel-rust = ">=0.1, <0.5"`). No
  code changes; the package builds and its tests pass on 0.4.

## [0.1.2] - 2026-12-09

### Changed

- The `laravel` feature now accepts Laravel Rust 0.3 as well as 0.1 and 0.2 (`laravel-rust = ">=0.1, <0.4"`). No
  code changes; the package builds and its tests pass on 0.3.

## [0.1.1] - 2026-12-05

### Changed

- The `laravel` feature now accepts Laravel Rust 0.2 as well as 0.1 (`laravel-rust = ">=0.1, <0.3"`). No code
  changes; the package builds and its tests pass on both lines.

## [0.1.0] - 2026-12-02

First release, the Laravel Rust counterpart of `mpociot/vat-calculator`, `ibericode/vat` and `dragonbe/vies`.

### Added

- Offline validation of VAT numbers with country-specific format and check digit rules for the 27 EU member states,
  Northern Ireland (`XI`), Great Britain (`GB`, including `GD` and `HA`), Switzerland (`CHE-...` with `MWST`, `TVA` or
  `IVA`) and Norway (`MVA`). Normalization of separators and case, Greek `EL` and `GR`, default country for numbers
  without prefix.
- `ViesClient` for the official VIES REST API: consultation numbers (`requestIdentifier`), approximate trader matching,
  the test service and `check-status`. `HmrcClient` for HMRC's "Check a UK VAT number" v2 with OAuth client credentials
  and token caching.
- Typed errors that tell an invalid number from service downtime, timeouts, refusals and bad credentials. Client secrets
  never appear in errors, logs or `Debug` output.
- `VatChecker` that routes by country, with optional caching through the `VatCache` trait and a `MemoryCache`.
- Rates per country (EU from TEDB, UK, CH, NO) with `data/VERSION`, `data/SOURCES.md` and an update procedure.
- `Calculator` with exact decimal net, tax and gross, and the `treatment` reverse charge helper.
- `laravel` feature (default): `VatConfig` section (`VAT_*` and `HMRC_*` variables), `VatServiceProvider`, the
  `VatNumberRule` validation rule (format, checksum and online variants with an outage policy) and the `vat:check`
  command.

Examples are in [`examples/`](examples).
