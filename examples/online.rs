//! Ask VIES (or HMRC) about a number without the framework.
//!
//! ```shell
//! cargo run --example online --no-default-features -- DE136695976
//! ```
//!
//! Set `HMRC_CLIENT_ID` and `HMRC_CLIENT_SECRET` to check `GB` numbers too.

use laravel_vat::{Error, HmrcClient, HmrcSettings, VatChecker, ViesClient, ViesSettings};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input = std::env::args().nth(1).unwrap_or_else(|| "DE136695976".to_owned());
    let mut checker = VatChecker::new(ViesClient::new(ViesSettings::default())?);

    if let (Ok(id), Ok(secret)) = (std::env::var("HMRC_CLIENT_ID"), std::env::var("HMRC_CLIENT_SECRET")) {
        checker = checker.with_hmrc(HmrcClient::new(HmrcSettings::new(id, secret))?);
    }

    match checker.check(&input, None).await {
        Ok(check) if check.valid => println!("registered: {:?} {:?}", check.name, check.address),
        Ok(_) => println!("not registered"),
        Err(error) if error.is_invalid_number() => println!("not a VAT number: {error}"),
        Err(error) if error.is_service_unavailable() => println!("try again later: {error}"),
        Err(error @ Error::Unsupported { .. }) => println!("no online check: {error}"),
        Err(error) => println!("failed: {error}"),
    }

    Ok(())
}
