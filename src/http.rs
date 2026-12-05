use std::sync::Once;
use std::time::Duration;

use crate::error::{Error, Result};

/// reqwest is built without a crypto provider and panics building any client without one.
fn install_tls_provider() {
    static INSTALL: Once = Once::new();

    INSTALL.call_once(|| {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            // rustls deprecates the ring provider (no post-quantum key exchange), but the
            // alternative compiles aws-lc's C sources, which laravel-rust avoids too.
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
    });
}

pub(crate) fn build_client(timeout: Duration, connect_timeout: Duration) -> Result<reqwest::Client> {
    install_tls_provider();

    reqwest::Client::builder()
        .timeout(timeout)
        .connect_timeout(connect_timeout)
        .user_agent(concat!("laravel-vat/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| Error::Config(error.without_url().to_string()))
}
