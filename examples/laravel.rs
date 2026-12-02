//! A signup form with a VAT number that is checked online, and the `vat:check` command.
//!
//! ```shell
//! VAT_DEFAULT_COUNTRY=DE cargo run --example laravel
//! ```

use laravel::Application;
use laravel::prelude::*;
use laravel_vat::{VatNumberRule, VatServiceProvider};

#[laravel::input]
#[validate(anyone)]
struct Company {
    #[validate(required)]
    name: String,
    #[validate(required)]
    country: String,
    #[validate(required, VatNumberRule::online().country_field("country"))]
    vat_id: String,
}

async fn register(Valid(company): Valid<Company>) -> String {
    format!("Registered {} ({})", company.name, company.vat_id)
}

#[tokio::main]
async fn main() -> laravel::Result<()> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(VatServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post("/companies", register);
            });
        })
        .create();

    app.boot().await?;
    println!("Application booted with VAT support.");

    Ok(())
}
