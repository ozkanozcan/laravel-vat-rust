//! Validate VAT numbers, look up rates and calculate prices without the framework or the network.
//!
//! ```shell
//! cargo run --example offline --no-default-features -- DE136695976
//! ```

use laravel_vat::{Calculator, Country, VatNumber, rates, treatment};
use rust_decimal::Decimal;

fn main() {
    let input = std::env::args().nth(1).unwrap_or_else(|| "DE 136.695.976".to_owned());

    match VatNumber::parse(&input) {
        Ok(number) => {
            println!(
                "{} is a valid {} VAT number",
                number.formatted(),
                number.country().name()
            );

            if let Some(rates) = rates::rates(number.country()) {
                println!(
                    "standard rate {}%, reduced {:?} (data of {})",
                    rates.standard,
                    rates.reduced,
                    rates::data_version()
                );

                if let Ok(amounts) = Calculator::new().from_net(Decimal::new(10000, 2), rates.standard) {
                    println!("100.00 net is {} gross, {} of it tax", amounts.gross, amounts.tax);
                }
            }

            let sale = treatment(Country::Fr, number.country(), true);

            println!("a sale from France to this business: {sale:?}");
        }
        Err(error) => println!("{input}: {error}"),
    }
}
