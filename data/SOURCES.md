# Rate data sources

`rates.csv` holds the standard rate, the reduced rates, the super-reduced rate and the parking rate
per country, as percentages. `VERSION` is the date the data was collected.

## EU member states (27)

Source: the European Commission's **Taxes in Europe Database (TEDB)**, the official register of
national VAT rates, which the Commission describes at
<https://taxation-customs.ec.europa.eu/taxation/vat/vat-directive/vat-rates_en>. Member states supply
the data themselves.

Collected with the TEDB VAT retrieval web service (`retrieveVatRates`, WSDL at
<https://ec.europa.eu/taxation_customs/tedb/ws/VatRetrievalService.wsdl>) with `situationOn`
2026-12-02. Every country's `STANDARD` rate and the distinct `REDUCED_RATE`, `SUPER_REDUCED_RATE` and
`PARKING_RATE` values were taken.

Curation: TEDB also lists rates that apply only in parts of a country (the Azores and Madeira, the
French overseas departments and Corsica, Austrian Jungholz and Mittelberg, some Greek islands, the
Spanish Canary entry). They are left out here so a country has one set of rates; the `note` column
says where that happened. Zero rates and exemptions are not listed.

## Northern Ireland and Great Britain

Source: GOV.UK, "VAT rates" (<https://www.gov.uk/vat-rates>): standard 20%, reduced 5%, zero 0%.
Northern Ireland uses the UK rates.

## Switzerland

Source: Swiss Federal Tax Administration (ESTV), VAT rates in force since 1 January 2024: 8.1%
standard, 2.6% reduced, 3.8% accommodation
(<https://www.estv.admin.ch/estv/en/home/value-added-tax.html>). The ESTV pages were not reachable
when the data was collected; the figures were cross-checked against secondary sources and are marked
unverified against the official site.

## Norway

Source: Skatteetaten (Norwegian Tax Administration), VAT rates: 25% standard, 15% food, 12%
passenger transport, accommodation and culture, 11.11% raw fish
(<https://www.skatteetaten.no/en/business-and-organisation/vat-and-duties/vat/>). The Skatteetaten
pages were not reachable when the data was collected; the figures were cross-checked against secondary
sources and are marked unverified against the official site.

## How to update

Rates change, usually on 1 January or 1 July.

1. Re-run the TEDB query for the date you need (the request is a SOAP `retrieveVatRatesReqMsg`
   with `memberStates/isoCode` and `situationOn`), or read the country's rates in the TEDB web
   application at <https://ec.europa.eu/taxation_customs/tedb/>.
2. Edit `data/rates.csv`: percentages as plain decimals, several rates separated by `|`.
3. Set `data/VERSION` to the new date (`YYYY-MM-DD`).
4. Run `cargo test`. The tests check that every country has a row and that the file parses.
5. Add a line to `CHANGELOG.md`.

Applications that cannot wait for a release can build their own table with
`RateTable::from_csv(text)` and use it instead of the bundled one.
